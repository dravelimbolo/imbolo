<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef } from "vue";

import { t } from "../api/language";
import Icone from "./Icone.vue";

/** Affiche un mot de passe à la demande. Il est masqué de nouveau à l'envoi. */
defineProps<{
  /** Nom de la saisie à afficher. */
  nom: string;
}>();
const visible = defineModel<boolean>({ required: true });
const button = useTemplateRef<HTMLButtonElement>("button");
let form: HTMLFormElement | null = null;

// Le navigateur ne doit pas retenir la saisie comme un texte ordinaire.
const hide = () => (visible.value = false);
onMounted(() => {
  form = button.value?.form ?? null;
  form?.addEventListener("submit", hide);
});
onBeforeUnmount(() => form?.removeEventListener("submit", hide));
</script>

<template>
  <button
    ref="button"
    class="oeil"
    type="button"
    :aria-label="t('Afficher le mot de passe')"
    :aria-controls="nom"
    :aria-pressed="visible"
    @click="visible = !visible"
  >
    <Icone nom="eye" />
    <Icone nom="eye-off" />
  </button>
</template>
