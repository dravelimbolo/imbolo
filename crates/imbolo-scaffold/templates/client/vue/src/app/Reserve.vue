<script setup lang="ts">
import { watchEffect } from "vue";
import { RouterView, useRoute, useRouter } from "vue-router";

import { t } from "../api/language";
import { Alerte } from "../ui";
import { useSession } from "./session";

// Écrans réservés aux personnes connectées.
const { data: session, error, isPending } = useSession();
const route = useRoute();
const router = useRouter();
const { fullPath } = route;

watchEffect(() => {
  if (session.value === null)
    void router.replace({
      path: "/auth/connexion",
      query: { suite: fullPath },
    });
});
</script>

<template>
  <p v-if="isPending" role="status">{{ t("Chargement…") }}</p>
  <Alerte v-else-if="error" genre="erreur">{{ error.message }}</Alerte>
  <RouterView v-else-if="session" />
</template>
