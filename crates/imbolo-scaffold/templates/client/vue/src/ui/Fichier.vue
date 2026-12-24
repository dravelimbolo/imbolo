<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ nom: string; libelle: string }>();
</script>

<template>
  <div :class="classes.champ">
    <label :class="classes.libelle" :for="nom">{{ libelle }}</label>
    <input :id="nom" :class="classes.saisie" :name="nom" type="file" required />
  </div>
</template>
