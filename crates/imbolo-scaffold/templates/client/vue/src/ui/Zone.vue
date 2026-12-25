<script setup lang="ts">
import { ref } from "vue";

import { classes } from "./classes";
import Libelle from "./Libelle.vue";

interface Props {
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: string | null;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

// Texte de plusieurs lignes.
const { valeur } = defineProps<Props>();
const saisie = ref(valeur ?? "");
</script>

<template>
  <div :class="classes.champ">
    <Libelle :nom="nom" :libelle="libelle" :facultatif="facultatif" />
    <p v-if="aide" :id="`${nom}-aide`" :class="classes.aide">{{ aide }}</p>
    <textarea
      :id="nom"
      v-model="saisie"
      :class="classes.saisie"
      :name="nom"
      rows="6"
      :required="!facultatif"
      :aria-invalid="erreur ? true : undefined"
      :aria-describedby="
        [aide && `${nom}-aide`, erreur && `${nom}-erreur`]
          .filter(Boolean)
          .join(' ') || undefined
      "
    />
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
