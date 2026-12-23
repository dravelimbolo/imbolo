<script setup lang="ts">
defineProps<{ genre: "erreur" | "succes" }>();
</script>

<template>
  <div
    :class="`alerte alerte-${genre}`"
    :role="genre === 'erreur' ? 'alert' : 'status'"
  >
    <strong>{{ genre === "erreur" ? "À corriger" : "C'est fait" }}</strong>
    <p class="message"><slot /></p>
  </div>
</template>
