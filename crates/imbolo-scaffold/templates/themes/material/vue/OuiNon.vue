<script setup lang="ts">
import { ref } from "vue";
import { VField } from "vuetify/components/VField";

import { t } from "../api/language";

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
  <div>
    <!-- La liste du navigateur reste la plus simple au clavier et sur un téléphone. -->
    <VField
      :id="nom"
      :label="filtre ? libelle : `${libelle} ${t('(facultatif)')}`"
      active
      variant="outlined"
    >
      <template #default="{ props }">
        <select v-bind="props" :id="nom" v-model="choix" :name="nom">
          <option value="">
            {{ filtre ? t("Tous") : t("Non renseigné") }}
          </option>
          <option value="true">{{ t("Oui") }}</option>
          <option value="false">{{ t("Non") }}</option>
        </select>
      </template>
    </VField>
  </div>
</template>
