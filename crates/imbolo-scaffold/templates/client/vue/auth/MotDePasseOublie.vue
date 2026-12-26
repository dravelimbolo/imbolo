<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query";
import { RouterLink } from "vue-router";

import { askForLink } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
import { Alerte, Bouton, Champ } from "../../ui";
import MessageEnvoye from "./MessageEnvoye.vue";

const { mutate, error, isPending, isSuccess } = useMutation({
  mutationFn: (form: FormData) => askForLink(text(form, "email")),
});
</script>

<template>
  <MessageEnvoye v-if="isSuccess" />
  <div v-else class="porte">
    <h1>{{ t("Mot de passe oublié") }}</h1>
    <form class="formulaire" @submit="mutate(sent($event))">
      <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
      <Champ
        nom="email"
        :libelle="t('Adresse électronique')"
        type="email"
        :aide="t('Celle de votre compte')"
        autocomplete="username"
        :erreur="fieldsOf(error).email"
      />
      <Bouton :en-cours="isPending">{{ t("Recevoir un lien") }}</Bouton>
    </form>
    <p>
      <RouterLink to="/auth/connexion">{{
        t("Revenir à la connexion")
      }}</RouterLink>
    </p>
  </div>
</template>
