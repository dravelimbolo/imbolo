<script setup lang="ts">
import { ref } from "vue";

import { classes } from "./classes";
import Libelle from "./Libelle.vue";

interface Props {
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: string | number | null;
  type?: string;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

// Les autres attributs, comme autocomplete, vont sur la saisie.
defineOptions({ inheritAttrs: false });
const { valeur, type = "text" } = defineProps<Props>();
const saisie = ref(valeur);
</script>

<template>
  <div :class="classes.champ">
    <Libelle :nom="nom" :libelle="libelle" :facultatif="facultatif" />
    <p v-if="aide" :id="`${nom}-aide`" :class="classes.aide">{{ aide }}</p>
    <input
      :id="nom"
      v-model="saisie"
      :class="classes.saisie"
      :name="nom"
      :type="type"
      autocomplete="off"
      :required="!facultatif"
      :aria-invalid="erreur ? true : undefined"
      :aria-describedby="
        [aide && `${nom}-aide`, erreur && `${nom}-erreur`]
          .filter(Boolean)
          .join(' ') || undefined
      "
      v-bind="$attrs"
    />
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
