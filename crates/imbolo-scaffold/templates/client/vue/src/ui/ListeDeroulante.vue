<script setup lang="ts">
import { ref } from "vue";

import { shownChoice } from "../api/display";
import { t } from "../api/language";
import { classes } from "./classes";
import Libelle from "./Libelle.vue";

interface Props {
  nom: string;
  libelle: string;
  /** Valeurs fixes : `en_attente` s'affiche « En attente ». */
  valeurs: readonly string[];
  /** Valeur de départ. */
  valeur?: string | null;
  aide?: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

// Une valeur parmi des valeurs fixes.
const { valeur } = defineProps<Props>();
const saisie = ref(valeur ?? "");
</script>

<template>
  <div :class="classes.champ">
    <Libelle
      :nom="nom"
      :libelle="libelle"
      :facultatif="facultatif && !filtre"
    />
    <p v-if="aide" :id="`${nom}-aide`" :class="classes.aide">{{ aide }}</p>
    <select
      :id="nom"
      v-model="saisie"
      :class="classes.choix"
      :name="nom"
      :required="!facultatif && !filtre"
      :aria-invalid="erreur ? true : undefined"
      :aria-describedby="
        [aide && `${nom}-aide`, erreur && `${nom}-erreur`]
          .filter(Boolean)
          .join(' ') || undefined
      "
    >
      <option value="">
        {{
          filtre ? t("Tous") : facultatif ? t("Non renseigné") : t("Choisir")
        }}
      </option>
      <option v-for="element in valeurs" :key="element" :value="element">
        {{ shownChoice(element) }}
      </option>
    </select>
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
