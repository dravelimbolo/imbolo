<script setup lang="ts">
import { classes } from "./classes";

defineProps<{ legende: string }>();
</script>

<template>
  <!-- Sur un petit écran, le tableau défile dans son cadre. -->
  <div
    :class="classes.cadre"
    role="region"
    :aria-label="legende"
    tabindex="0"
  >
    <table :class="classes.tableau">
      <caption v-text="legende" />
      <!-- thead et tbody. -->
      <slot />
    </table>
  </div>
</template>
