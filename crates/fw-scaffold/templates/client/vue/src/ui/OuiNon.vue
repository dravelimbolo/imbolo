<script setup lang="ts">
import { ref } from "vue";

import { t } from "../api/language";
import { classes } from "./classes";
import Libelle from "./Libelle.vue";

interface Props {
  nom: string;
  libelle: string;
  /** Valeur de départ. */
  valeur?: boolean | null;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

// Oui, non ou aucune réponse : sans valeur, Vue donnerait faux à un booléen.
const { valeur = undefined } = defineProps<Props>();
const choix = ref(valeur?.toString() ?? "");
</script>

<template>
  <div :class="classes.champ">
    <Libelle :nom="nom" :libelle="libelle" :facultatif="!filtre" />
    <select :id="nom" v-model="choix" :class="classes.choix" :name="nom">
      <option value="">
        {{ filtre ? t("Tous") : t("Non renseigné") }}
      </option>
      <option value="true">{{ t("Oui") }}</option>
      <option value="false">{{ t("Non") }}</option>
    </select>
  </div>
</template>
