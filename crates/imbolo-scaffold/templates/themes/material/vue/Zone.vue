<script setup lang="ts">
import { ref } from "vue";
import { VTextarea } from "vuetify/components/VTextarea";

import { t } from "../api/language";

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
  <div>
    <VTextarea
      :id="nom"
      v-model="saisie"
      :name="nom"
      rows="6"
      :label="facultatif ? `${libelle} ${t('(facultatif)')}` : libelle"
      :error="Boolean(erreur)"
      :required="!facultatif"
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
    />
    <p v-if="aide" :id="`${nom}-aide`" class="champ-aide">{{ aide }}</p>
    <p v-if="erreur" :id="`${nom}-erreur`" class="champ-erreur message">
      {{ erreur }}
    </p>
  </div>
</template>
