<script setup lang="ts">
import { ref } from "vue";
import { VTextField } from "vuetify/components/VTextField";

import { t } from "../api/language";
import Oeil from "./Oeil.vue";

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
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

// Les autres attributs, comme autocomplete, vont sur la saisie.
defineOptions({ inheritAttrs: false });
const { valeur, type = "text" } = defineProps<Props>();
const saisie = ref(valeur);
const visible = ref(false);
</script>

<template>
  <div>
    <VTextField
      :id="nom"
      v-model="saisie"
      :name="nom"
      :type="visible ? 'text' : type"
      :label="
        facultatif && !filtre ? `${libelle} ${t('(facultatif)')}` : libelle
      "
      :error="Boolean(erreur)"
      autocomplete="off"
      :required="!facultatif && !filtre"
      :aria-invalid="erreur ? true : undefined"
      :aria-describedby="
        [aide && `${nom}-aide`, erreur && `${nom}-erreur`]
          .filter(Boolean)
          .join(' ') || undefined
      "
      variant="outlined"
      color="primary"
      hide-details
      persistent-placeholder
      v-bind="$attrs"
    >
      <template v-if="type === 'password'" #append-inner>
        <Oeil v-model="visible" :nom="nom" />
      </template>
    </VTextField>
    <p v-if="aide" :id="`${nom}-aide`" class="champ-aide">{{ aide }}</p>
    <p v-if="erreur" :id="`${nom}-erreur`" class="champ-erreur message">
      {{ erreur }}
    </p>
  </div>
</template>
