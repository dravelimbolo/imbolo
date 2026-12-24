<script setup lang="ts">
import { useMutation, useQueryClient } from "@tanstack/vue-query";
import { useRouter } from "vue-router";

import { refreshLanguage, t } from "../api/language";
import { signOut } from "../api/session";
import { Bouton } from "../ui";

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
</script>

<template>
  <Bouton
    class="compte"
    genre="discret"
    type="button"
    :en-cours="isPending"
    @click="mutate()"
  >
    {{ isError ? t("Réessayer de se déconnecter") : t("Se déconnecter") }}
  </Bouton>
</template>
