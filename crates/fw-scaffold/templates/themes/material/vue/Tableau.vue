<script setup lang="ts">
import { VTable } from "vuetify/components/VTable";

defineProps<{ legende: string }>();
</script>

<template>
  <!-- Sur un petit écran, le tableau défile dans son cadre. -->
  <VTable class="tableau" role="region" :aria-label="legende" tabindex="0">
    <caption v-text="legende" />
    <!-- thead et tbody. -->
    <slot />
  </VTable>
</template>
