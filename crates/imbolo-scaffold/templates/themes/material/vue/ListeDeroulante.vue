<script setup lang="ts">
import { ref } from "vue";
import { VField } from "vuetify/components/VField";

import { shownChoice } from "../api/display";
import { t } from "../api/language";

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
  <div>
    <!-- La liste du navigateur reste la plus simple au clavier et sur un téléphone. -->
    <VField
      :id="nom"
      :label="
        facultatif && !filtre ? `${libelle} ${t('(facultatif)')}` : libelle
      "
      :error="Boolean(erreur)"
      active
      variant="outlined"
    >
      <template #default="{ props }">
        <select
          v-bind="props"
          :id="nom"
          v-model="saisie"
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
              filtre
                ? t("Tous")
                : facultatif
                  ? t("Non renseigné")
                  : t("Choisir")
            }}
          </option>
          <option v-for="element in valeurs" :key="element" :value="element">
            {{ shownChoice(element) }}
          </option>
        </select>
      </template>
    </VField>
    <p v-if="aide" :id="`${nom}-aide`" class="champ-aide">{{ aide }}</p>
    <p v-if="erreur" :id="`${nom}-erreur`" class="champ-erreur message">
      {{ erreur }}
    </p>
  </div>
</template>
