<script setup lang="ts">
import { ref } from "vue";

import { classes } from "./classes";

const { valeur } = defineProps<{
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: boolean;
}>();
const choix = ref(valeur);
</script>

<template>
  <div :class="classes.case.cadre">
    <label :class="classes.case.libelle">
      <input
        v-model="choix"
        :class="classes.case.saisie"
        :name="nom"
        type="checkbox"
      />
      {{ libelle }}
    </label>
  </div>
</template>
