<script setup lang="ts">
import { VCard, VCardText } from "vuetify/components/VCard";

defineProps<{ titre: string; message: string }>();
</script>

<template>
  <VCard variant="outlined">
    <VCardText class="carte-contenu">
      <h2>{{ titre }}</h2>
      <p>{{ message }}</p>
      <!-- Action qui remplit la liste. -->
      <slot />
    </VCardText>
  </VCard>
</template>
