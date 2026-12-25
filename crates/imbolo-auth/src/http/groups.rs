//! Adresses des groupes et des droits, réservées à l'administrateur.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use imbolo_runtime::Result;
use imbolo_runtime::access::{Access, Identity, Routes};
use imbolo_runtime::input::{Input, Path, Query};
use imbolo_runtime::page::Total;
use imbolo_runtime::utoipa::{self, ToSchema};
use serde::{Deserialize, Serialize};

use super::{Listing, Service};
use crate::{ADMINISTRATOR, Accounts, Group, MAXIMUM_PAGE, Member, Scope};

/// Droits d'un même élément.
#[derive(Serialize, ToSchema)]
struct ScopeResponse {
    title: &'static str,
    permissions: &'static [&'static str],
}

impl From<&Scope> for ScopeResponse {
    fn from(&Scope { title, permissions }: &Scope) -> Self {
        Self { title, permissions }
    }
}

#[derive(Serialize, ToSchema)]
struct GroupResponse {
    name: String,
    /// Nombre de comptes membres.
    members: u64,
    permissions: Vec<String>,
}

impl From<Group> for GroupResponse {
    fn from(group: Group) -> Self {
        Self {
            name: group.name,
            members: group.members,
            permissions: group.permissions,
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct NewGroup {
    /// En minuscules, comme `redacteurs`.
    name: String,
    permissions: Vec<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Permissions {
    permissions: Vec<String>,
}

#[derive(Serialize, ToSchema)]
struct MemberResponse {
    email: String,
    #[serde(flatten)]
    identity: Identity,
    /// Droits accordés à ce compte seul, sans ceux de ses groupes.
    direct_permissions: Vec<String>,
}

impl From<Member> for MemberResponse {
    fn from(member: Member) -> Self {
        Self {
            email: member.email,
            identity: member.identity,
            direct_permissions: member.direct_permissions,
        }
    }
}

/// Aucun droit ne remplace ici le rôle `admin` : sinon, une personne s'en donnerait d'autres.
pub(super) fn routes() -> Routes<Arc<Accounts>> {
    let administrator = Access::Role(ADMINISTRATOR);
    Routes::new()
        .get("/droits", administrator, scopes)
        .summary("Droits : lister")
        .description("Droits exigés par le code de l'application.")
        .returns_list::<ScopeResponse>(StatusCode::OK)
        .get("/groupes", administrator, list)
        .summary("Groupes : lister")
        .parameters::<Listing>()
        .returns_list::<GroupResponse>(StatusCode::OK)
        .post("/groupes", administrator, add)
        .summary("Groupe : ajouter")
        .description("Les comptes qui portent déjà ce rôle en deviennent membres.")
        .accepts::<NewGroup>()
        .returns::<GroupResponse>(StatusCode::CREATED)
        .put("/groupes/{name}/droits", administrator, set_of_group)
        .summary("Remplacer les droits d'un groupe")
        .accepts::<Permissions>()
        .returns::<GroupResponse>(StatusCode::OK)
        .delete("/groupes/{name}", administrator, delete)
        .summary("Groupe : supprimer")
        .description("Ses membres perdent aussitôt ses droits.")
        .answers(StatusCode::NO_CONTENT)
        .get("/comptes/{id}", administrator, find)
        .summary("Compte : lire")
        .returns::<MemberResponse>(StatusCode::OK)
        .put("/comptes/{id}/droits", administrator, set_of_account)
        .summary("Remplacer les droits propres à un compte")
        .accepts::<Permissions>()
        .returns::<MemberResponse>(StatusCode::OK)
}

async fn scopes(State(accounts): Service) -> Json<Vec<ScopeResponse>> {
    Json(accounts.scopes().iter().map(Into::into).collect())
}

/// Une application a peu de groupes : la page est découpée ici, pas dans la base.
async fn list(
    State(accounts): Service,
    Query(Listing { page, size, search }): Query<Listing>,
) -> Result<(Total, Json<Vec<GroupResponse>>)> {
    let search = search.trim().to_lowercase();
    let mut groups = accounts.groups().await?;
    groups.retain(|group| group.name.contains(&search));
    let total = Total(groups.len() as u64);
    let size = size.clamp(1, MAXIMUM_PAGE);
    let first = usize::try_from(page.saturating_mul(size)).unwrap_or(usize::MAX);
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    let groups = groups.into_iter().skip(first).take(size);
    Ok((total, Json(groups.map(Into::into).collect())))
}

async fn add(
    State(accounts): Service,
    Input(NewGroup { name, permissions }): Input<NewGroup>,
) -> Result<(StatusCode, Json<GroupResponse>)> {
    let group = accounts.add_group(&name, permissions).await?;
    Ok((StatusCode::CREATED, Json(group.into())))
}

async fn set_of_group(
    State(accounts): Service,
    Path(name): Path<String>,
    Input(Permissions { permissions }): Input<Permissions>,
) -> Result<Json<GroupResponse>> {
    let group = accounts.set_group_permissions(&name, permissions).await?;
    Ok(Json(group.into()))
}

async fn delete(State(accounts): Service, Path(name): Path<String>) -> Result<StatusCode> {
    accounts.delete_group(&name).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn find(State(accounts): Service, Path(id): Path<i64>) -> Result<Json<MemberResponse>> {
    Ok(Json(accounts.member(id).await?.into()))
}

async fn set_of_account(
    State(accounts): Service,
    Path(id): Path<i64>,
    Input(Permissions { permissions }): Input<Permissions>,
) -> Result<Json<MemberResponse>> {
    let member = accounts.set_permissions(id, permissions).await?;
    Ok(Json(member.into()))
}
