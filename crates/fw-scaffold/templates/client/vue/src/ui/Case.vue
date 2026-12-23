<script setup lang="ts">
import { ref } from "vue";

const { valeur } = defineProps<{
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: boolean;
}>();
const choix = ref(valeur);
</script>

<template>
  <div class="champ case">
    <label>
      <input v-model="choix" :name="nom" type="checkbox" /> {{ libelle }}
    </label>
  </div>
</template>
