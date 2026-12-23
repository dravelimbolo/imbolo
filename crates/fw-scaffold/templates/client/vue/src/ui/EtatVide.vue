<script setup lang="ts">
defineProps<{ titre: string; message: string }>();
</script>

<template>
  <div class="etat-vide">
    <h2>{{ titre }}</h2>
    <p>{{ message }}</p>
    <!-- Action qui remplit la liste. -->
    <slot />
  </div>
</template>
