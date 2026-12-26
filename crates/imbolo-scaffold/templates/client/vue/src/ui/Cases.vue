<script setup lang="ts">
import { computed, ref } from "vue";

import { type Choice, withLinked } from "../api/choices";
import { t } from "../api/language";
import { classes } from "./classes";

interface Props {
  nom: string;
  libelle: string;
  /** Identifiants enregistrés, et leurs noms dans le même ordre. */
  valeurs?: readonly number[];
  textes?: readonly string[];
  /** Absents pendant le chargement. */
  choix?: readonly Choice[];
  erreur?: string;
}

// Plusieurs éléments à cocher. Ceux déjà enregistrés sont toujours proposés.
const { valeurs = [], textes, choix } = defineProps<Props>();
const chosen = ref([...valeurs]);
const proposed = computed(() => withLinked(choix, valeurs, textes));
</script>

<template>
  <fieldset
    :class="classes.champ"
    :aria-describedby="erreur ? `${nom}-erreur` : undefined"
  >
    <legend :class="classes.libelle">
      {{ libelle }}
      <span :class="classes.option">{{ t("(facultatif)") }}</span>
    </legend>
    <p v-if="choix && proposed.length === 0" :class="classes.aide">
      {{ t("Aucun choix pour le moment") }}
    </p>
    <div
      v-for="{ id, label } in proposed"
      :key="id"
      :class="classes.case.cadre"
    >
      <label :class="classes.case.libelle">
        <input
          v-model="chosen"
          :class="classes.case.saisie"
          :name="nom"
          type="checkbox"
          :value="id"
        />
        {{ label }}
      </label>
    </div>
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </fieldset>
</template>
