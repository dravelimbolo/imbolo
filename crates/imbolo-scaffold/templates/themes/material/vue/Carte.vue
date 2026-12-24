<script setup lang="ts">
import { VCard, VCardText } from "vuetify/components/VCard";

defineProps<{ titre: string }>();
</script>

<template>
  <VCard tag="section" variant="outlined">
    <VCardText class="carte-contenu">
      <h2>{{ titre }}</h2>
      <slot />
    </VCardText>
  </VCard>
</template>
