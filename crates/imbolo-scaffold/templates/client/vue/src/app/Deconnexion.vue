<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query";
import { computed } from "vue";
import { useRouter } from "vue-router";

import { refreshLanguage, t } from "../api/language";
import { signOut } from "../api/session";
import { Icone } from "../ui";

const queries = useQueryClient();
const router = useRouter();
const { mutate, isError, isPending } = useMutation({
  mutationFn: signOut,
  onSuccess: async () => {
    await router.push("/");
    // Rien de ce que cette personne a lu ne doit rester en mémoire.
    await queries.resetQueries();
    refreshLanguage();
  },
});
const label = computed(() =>
  isError.value ? t("Réessayer de se déconnecter") : t("Se déconnecter"),
);
</script>

<template>
  <button
    class="outil"
    type="button"
    :title="label"
    :disabled="isPending"
    @click="mutate()"
  >
    <Icone nom="log-out" />
    <span :class="{ lu: !isError }">{{ label }}</span>
  </button>
</template>
