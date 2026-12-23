<script setup lang="ts">
import { t } from "../api/language";
</script>

<template>
  <h1>{{ t("Bienvenue") }}</h1>
  <p>
    {{
      t("Cette page se modifie dans {fichier}.", {
        fichier: "client/src/pages/Accueil.vue",
      })
    }}
  </p>
</template>
