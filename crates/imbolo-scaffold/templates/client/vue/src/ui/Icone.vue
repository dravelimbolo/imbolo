<script setup lang="ts">
import planche from "./icones.svg";

// Dessin de Lucide. Il accompagne un texte et n'est jamais lu.
const { nom = "layers" } = defineProps<{ nom?: string }>();
</script>

<template>
  <svg class="icone" aria-hidden="true">
    <use :href="`${planche}#${nom}`" />
  </svg>
</template>
