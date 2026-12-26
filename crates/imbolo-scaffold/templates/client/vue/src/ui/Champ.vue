<script setup lang="ts">
import { ref } from "vue";

import { classes } from "./classes";
import Libelle from "./Libelle.vue";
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

/** Garde le texte saisi : v-model ferait d'un prix un nombre arrondi. */
function keep(event: Event) {
  saisie.value = (event.target as HTMLInputElement).value;
}
</script>

<template>
  <div :class="classes.champ">
    <Libelle
      :nom="nom"
      :libelle="libelle"
      :facultatif="facultatif && !filtre"
    />
    <p v-if="aide" :id="`${nom}-aide`" :class="classes.aide">{{ aide }}</p>
    <div :class="{ secret: type === 'password' }">
      <input
        :id="nom"
        :value="saisie"
        :class="classes.saisie"
        :name="nom"
        :type="visible ? 'text' : type"
        autocomplete="off"
        :required="!facultatif && !filtre"
        :aria-invalid="erreur ? true : undefined"
        :aria-describedby="
          [aide && `${nom}-aide`, erreur && `${nom}-erreur`]
            .filter(Boolean)
            .join(' ') || undefined
        "
        v-bind="$attrs"
        @input="keep"
      />
      <Oeil v-if="type === 'password'" v-model="visible" :nom="nom" />
    </div>
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
