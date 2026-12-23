<script setup lang="ts">
defineProps<{ titre: string }>();
</script>

<template>
  <section class="carte">
    <h2>{{ titre }}</h2>
    <slot />
  </section>
</template>
