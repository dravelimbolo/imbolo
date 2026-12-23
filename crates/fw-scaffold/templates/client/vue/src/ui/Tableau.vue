<script setup lang="ts">
defineProps<{ legende: string }>();
</script>

<template>
  <!-- Sur un petit écran, le tableau défile dans son cadre. -->
  <div class="tableau" role="region" :aria-label="legende" tabindex="0">
    <table>
      <caption v-text="legende" />
      <!-- thead et tbody. -->
      <slot />
    </table>
  </div>
</template>
