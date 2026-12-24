<script setup lang="ts">
import { onUnmounted, ref } from "vue";

import { t } from "../api/language";
import { copy, type Outcome, SHOWN } from "../ui/clipboard";

/** Bouton « Copier » et son résultat. `name` et `done` sont lus par un lecteur d'écran. */
const { text, source } = defineProps<{
  text: string;
  name: string;
  done: string;
  source: HTMLElement | null;
}>();

const outcome = ref<Outcome>("repos");
let timer = 0;
onUnmounted(() => window.clearTimeout(timer));

async function run() {
  window.clearTimeout(timer);
  if (!source) return;
  outcome.value = (await copy(text, source)) ? "reussite" : "echec";
  if (outcome.value === "reussite")
    timer = window.setTimeout(() => (outcome.value = "repos"), SHOWN);
}
</script>

<template>
  <button
    type="button"
    class="copier"
    :class="{ 'copie-reussie': outcome === 'reussite' }"
    :aria-label="outcome === 'reussite' ? t('Copié') : name"
    @click="run"
  >
    <span>{{ outcome === "reussite" ? t("Copié") : t("Copier") }}</span>
  </button>
  <p role="status" :class="outcome === 'echec' ? 'aide-copie' : 'discret'">
    <template v-if="outcome === 'reussite'">{{ done }}</template>
    <template v-else-if="outcome === 'echec'">{{
      t(
        "Copie automatique indisponible. Utilisez Ctrl+C, ⌘C ou le menu Copier.",
      )
    }}</template>
  </p>
</template>
