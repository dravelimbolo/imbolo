<script setup lang="ts">
import { LienBouton } from "../../ui";
</script>

<template>
  <!-- Même réponse que le compte existe ou non : rien n'est révélé. -->
  <h1>Consultez vos messages</h1>
  <p role="status">
    Si cette adresse peut être utilisée, un lien valable une heure vient d'être
    envoyé.
  </p>
  <p>Rien reçu ? Regardez dans les courriers indésirables.</p>
  <div class="actions">
    <LienBouton to="/auth/connexion" genre="secondaire">
      Revenir à la connexion
    </LienBouton>
  </div>
</template>
