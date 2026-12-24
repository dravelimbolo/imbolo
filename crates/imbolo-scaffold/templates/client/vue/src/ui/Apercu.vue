<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ adresse: string; libelle: string }>();
</script>

<template>
  <img :class="classes.apercu" :src="adresse" :alt="libelle" />
</template>
