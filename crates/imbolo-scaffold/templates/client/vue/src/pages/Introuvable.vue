<script setup lang="ts">
import { t } from "../api/language";
import { LienBouton } from "../ui";
</script>

<template>
  <h1>{{ t("Page introuvable") }}</h1>
  <p>{{ t("Cette adresse ne correspond à aucune page.") }}</p>
  <div class="actions">
    <LienBouton to="/">{{ t("Revenir à l'accueil") }}</LienBouton>
  </div>
</template>
