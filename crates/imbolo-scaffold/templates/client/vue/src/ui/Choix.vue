<script setup lang="ts">
import { computed, ref } from "vue";

import { type Choice, withCurrent } from "../api/choices";
import { t } from "../api/language";
import { classes } from "./classes";
import Libelle from "./Libelle.vue";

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
  <div :class="classes.champ">
    <Libelle
      :nom="nom"
      :libelle="libelle"
      :facultatif="facultatif && !filtre"
    />
    <select
      :id="nom"
      v-model="chosen"
      :class="classes.choix"
      :name="nom"
      :required="!facultatif && !filtre"
      :aria-invalid="erreur ? true : undefined"
      :aria-describedby="erreur ? `${nom}-erreur` : undefined"
    >
      <option value="">
        {{
          filtre ? t("Tous") : facultatif ? t("Non renseigné") : t("Choisir")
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
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
