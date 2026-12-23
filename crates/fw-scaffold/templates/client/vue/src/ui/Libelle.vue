<script setup lang="ts">
defineProps<{ nom: string; libelle: string; facultatif?: boolean }>();
</script>

<template>
  <label :for="nom">
    {{ libelle
    }}<span v-if="facultatif" class="champ-option"> (facultatif)</span>
  </label>
</template>
