<script setup lang="ts">
import { t } from "../api/language";
import { classes } from "./classes";

defineProps<{ nom: string; libelle: string; facultatif?: boolean }>();
</script>

<template>
  <label :class="classes.libelle" :for="nom">
    {{ libelle
    }}<span v-if="facultatif" :class="classes.option">{{
      ` ${t("(facultatif)")}`
    }}</span>
  </label>
</template>
