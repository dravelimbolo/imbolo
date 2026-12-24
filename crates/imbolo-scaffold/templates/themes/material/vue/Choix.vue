<script setup lang="ts">
import { computed, ref } from "vue";
import { VField } from "vuetify/components/VField";

import { type Choice, withCurrent } from "../api/choices";
import { t } from "../api/language";

interface Props {
  nom: string;
  libelle: string;
  /** Identifiant enregistré, et son nom. */
  valeur?: number | null;
  texte?: string | null;
  /** Absents pendant le chargement. */
  choix?: readonly Choice[];
  erreur?: string;
  facultatif?: boolean;
  /** Saisie d'une recherche : jamais obligatoire. */
  filtre?: boolean;
}

// Un élément parmi d'autres. Celui déjà enregistré est toujours proposé.
const { nom, libelle, valeur, texte, choix, erreur } = defineProps<Props>();
const chosen = ref(valeur?.toString() ?? "");
const proposed = computed(() => withCurrent(choix, valeur, texte));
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
          v-model="chosen"
          :name="nom"
          :required="!facultatif && !filtre"
          :aria-invalid="erreur ? true : undefined"
          :aria-describedby="erreur ? `${nom}-erreur` : undefined"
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
          <option
            v-for="{ id, label } in proposed"
            :key="id"
            :value="id.toString()"
          >
            {{ label }}
          </option>
        </select>
      </template>
    </VField>
    <p v-if="erreur" :id="`${nom}-erreur`" class="message">{{ erreur }}</p>
  </div>
</template>
