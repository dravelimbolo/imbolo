<script setup lang="ts">
import { VAlert } from "vuetify/components/VAlert";

defineProps<{ genre: "erreur" | "succes" }>();
</script>

<template>
  <VAlert
    :class="`alerte-${genre}`"
    :role="genre === 'erreur' ? 'alert' : 'status'"
    :title="genre === 'erreur' ? 'À corriger' : 'C\'est fait'"
    variant="text"
  >
    <p class="message"><slot /></p>
  </VAlert>
</template>
