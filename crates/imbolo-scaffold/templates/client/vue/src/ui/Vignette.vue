<script setup lang="ts">
import Icone from "./Icone.vue";

// Image d'un élément. Sans adresse, un dessin garde sa place.
defineProps<{ adresse?: string }>();
</script>

<template>
  <img
    v-if="adresse"
    class="objet-image"
    :src="adresse"
    alt=""
    loading="lazy"
  />
  <span v-else class="objet-image sans-image"><Icone nom="image" /></span>
</template>
