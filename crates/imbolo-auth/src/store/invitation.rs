//! Liens de choix d'un mot de passe.

use super::{Store, failed};
use imbolo_data::sea_orm::{self, ActiveValue::Set, entity::prelude::*};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "auth_invitations")]
pub struct Model {
    /// Empreinte du jeton, jamais le jeton.
    #[sea_orm(primary_key, auto_increment = false)]
    pub digest: String,
    pub email: String,
    pub expires_at: i64,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

impl Store {
    /// Ajoute un lien et retire ceux qui ont expiré.
    pub(crate) async fn add_invitation(
        &self,
        digest: String,
        email: &str,
        now: i64,
        expires_at: i64,
    ) -> imbolo_runtime::Result<()> {
        let expired = Entity::delete_many().filter(Column::ExpiresAt.lte(now));
        expired.exec(&self.0).await.map_err(failed)?;
        let invitation = ActiveModel {
            digest: Set(digest),
            email: Set(email.to_owned()),
            expires_at: Set(expires_at),
        };
        invitation.insert(&self.0).await.map(|_| ()).map_err(failed)
    }

    pub(crate) async fn invitation(
        &self,
        digest: &str,
        now: i64,
    ) -> imbolo_runtime::Result<Option<String>> {
        let query = Entity::find_by_id(digest).filter(Column::ExpiresAt.gt(now));
        let found = query.one(&self.0).await.map_err(failed)?;
        Ok(found.map(|invitation| invitation.email))
    }

    /// Utilise un lien et annule les autres de la même adresse.
    ///
    /// Si deux demandes arrivent ensemble, une seule supprime la ligne, donc une seule réussit.
    pub(crate) async fn take_invitation(
        &self,
        digest: &str,
        now: i64,
    ) -> imbolo_runtime::Result<Option<String>> {
        let Some(email) = self.invitation(digest, now).await? else {
            return Ok(None);
        };
        let deleted = Entity::delete_by_id(digest).exec(&self.0).await;
        if deleted.map_err(failed)?.rows_affected == 0 {
            return Ok(None);
        }
        self.forget_invitations(&email).await?;
        Ok(Some(email))
    }

    pub(crate) async fn forget_invitations(&self, email: &str) -> imbolo_runtime::Result<()> {
        forget(&self.0, email).await
    }
}

pub(super) async fn forget(
    database: &impl ConnectionTrait,
    email: &str,
) -> imbolo_runtime::Result<()> {
    let links = Entity::delete_many().filter(Column::Email.eq(email));
    links.exec(database).await.map(|_| ()).map_err(failed)
}
