<script setup lang="ts">
import { ref } from "vue";
import { VCheckbox } from "vuetify/components/VCheckbox";

const { valeur } = defineProps<{
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: boolean;
}>();
const choix = ref(valeur);
</script>

<template>
  <VCheckbox
    v-model="choix"
    :name="nom"
    :label="libelle"
    color="primary"
    hide-details
  />
</template>
