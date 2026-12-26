<script setup lang="ts">
import { RouterLink, useRoute } from "vue-router";

import { Icone } from "../ui";
import type { Screen } from "./screen";

defineProps<{ screens: Screen[] }>();
const route = useRoute();
/** Une section reste marquée sur ses formulaires. */
const isCurrent = (path: string) => `${route.path}/`.startsWith(`/${path}/`);
</script>

<template>
  <RouterLink
    v-for="{ path, title, icon } in screens"
    :key="path"
    :to="`/${path}`"
    :aria-current="isCurrent(path) ? 'page' : undefined"
  >
    <Icone :nom="icon" />{{ title }}
  </RouterLink>
</template>
