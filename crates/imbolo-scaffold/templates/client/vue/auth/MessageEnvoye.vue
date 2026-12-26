<script setup lang="ts">
import { t } from "../../api/language";
import { LienBouton } from "../../ui";
</script>

<template>
  <div class="porte">
    <!-- Même réponse que le compte existe ou non : rien n'est révélé. -->
    <h1>{{ t("Consultez vos messages") }}</h1>
    <p role="status">
      {{
        t(
          "Si cette adresse peut être utilisée, un lien valable une heure vient d'être envoyé.",
        )
      }}
    </p>
    <p>{{ t("Rien reçu ? Regardez dans les courriers indésirables.") }}</p>
    <div class="actions">
      <LienBouton to="/auth/connexion" genre="secondaire">
        {{ t("Revenir à la connexion") }}
      </LienBouton>
    </div>
  </div>
</template>
