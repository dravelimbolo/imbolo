<script setup lang="ts">
import { t } from "../api/language";
import { classes } from "./classes";

defineProps<{ genre: "erreur" | "succes" }>();
</script>

<template>
  <div
    :class="classes.alerte[genre]"
    :role="genre === 'erreur' ? 'alert' : 'status'"
  >
    <strong>{{
      genre === "erreur" ? t("À corriger") : t("C'est fait")
    }}</strong>
    <p class="message"><slot /></p>
  </div>
</template>
