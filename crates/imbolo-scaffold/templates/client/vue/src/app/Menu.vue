<script setup lang="ts">
import { computed } from "vue";
import { RouterLink, useRoute } from "vue-router";

import { t } from "../api/language";
import { canOpen } from "../api/session";
import { accounts, screens } from "../generated/screens";
import Deconnexion from "./Deconnexion.vue";
import { useSession } from "./session";

const { data: session } = useSession();
const route = useRoute();
/** Une section reste marquée sur ses formulaires. */
const isCurrent = (path: string) => `${route.path}/`.startsWith(`/${path}/`);
const links = computed(() =>
  screens.filter((screen) => canOpen(session.value, screen)),
);
</script>

<template>
  <nav
    v-if="links.length > 0 || accounts.length > 0"
    class="navigation"
    :aria-label="t('Menu principal')"
  >
    <RouterLink
      v-for="{ path, title } in links"
      :key="path"
      :to="`/${path}`"
      :aria-current="isCurrent(path) ? 'page' : undefined"
    >
      {{ title }}
    </RouterLink>
    <RouterLink
      v-if="accounts.length > 0 && session === null"
      class="compte"
      to="/auth/connexion"
    >
      {{ t("Se connecter") }}
    </RouterLink>
    <Deconnexion v-if="session" />
  </nav>
</template>
