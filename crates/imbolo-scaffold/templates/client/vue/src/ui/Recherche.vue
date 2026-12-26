<script setup lang="ts">
import { t } from "../api/language";
import Icone from "./Icone.vue";

// Texte à chercher dans une liste.
defineProps<{ libelle: string; valeur?: string }>();
</script>

<template>
  <div class="loupe">
    <input
      id="search"
      name="search"
      type="search"
      autocomplete="off"
      :value="valeur"
      :aria-label="libelle"
      :placeholder="libelle"
    />
    <button type="submit" :aria-label="t('Rechercher')">
      <Icone nom="search" />
    </button>
  </div>
</template>
