<script setup lang="ts">
import { ref, useTemplateRef } from "vue";

import { boxesOf, digitsOf, moveToEnd } from "../api/digits";
import { t } from "../api/language";
import { classes } from "./classes";

/** Code du téléphone, dans six cases, ou code de secours. La saisie reste un seul champ. */
interface Props {
  nom: string;
  /** Message de l'API pour ce champ. */
  erreur?: string;
  facultatif?: boolean;
}

defineProps<Props>();
const isBackup = ref(false);
const code = ref("");
const field = useTemplateRef<HTMLInputElement>("field");

function keep(event: Event) {
  const input = event.target as HTMLInputElement;
  code.value = isBackup.value ? input.value : digitsOf(input.value);
  // Un caractère refusé ne change pas `code` : la saisie est corrigée ici.
  input.value = code.value;
}

function toEnd(event: Event) {
  if (!isBackup.value) moveToEnd(event);
}

function change() {
  isBackup.value = !isBackup.value;
  code.value = "";
  field.value?.focus();
}
</script>

<template>
  <div :class="classes.champ">
    <label :class="classes.libelle" :for="nom">
      {{ isBackup ? t("Code de secours") : t("Code à 6 chiffres") }}
    </label>
    <p :id="`${nom}-aide`" :class="classes.aide">
      {{
        isBackup
          ? t("Un des codes gardés à l'activation. Il ne sert qu'une fois.")
          : t("Il s'affiche dans l'application de votre téléphone.")
      }}
    </p>
    <div class="chiffres" :class="{ 'en-cases': !isBackup }">
      <input
        :id="nom"
        ref="field"
        :value="code"
        :class="isBackup ? classes.saisie : undefined"
        :name="nom"
        :inputmode="isBackup ? 'text' : 'numeric'"
        autocomplete="one-time-code"
        :required="!facultatif"
        :aria-invalid="erreur ? true : undefined"
        :aria-describedby="erreur ? `${nom}-aide ${nom}-erreur` : `${nom}-aide`"
        @input="keep"
        @focus="toEnd"
        @click="toEnd"
        @keyup="toEnd"
      />
      <div class="cases-code" aria-hidden="true">
        <span
          v-for="{ rank, digit, active } in boxesOf(code)"
          :key="rank"
          :class="{ active }"
          >{{ digit }}</span
        >
      </div>
    </div>
    <button class="autre" type="button" @click="change">
      {{
        isBackup
          ? t("Utiliser le code du téléphone")
          : t("Utiliser un code de secours")
      }}
    </button>
    <p v-if="erreur" :id="`${nom}-erreur`" :class="classes.erreur">
      {{ erreur }}
    </p>
  </div>
</template>
