<script setup lang="ts">
import { useMutation, useQuery } from "@tanstack/vue-query";
import { computed } from "vue";
import { useRoute, useRouter } from "vue-router";

import { choosePassword, registration } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
import { announce } from "../../app/notice";
import { Alerte, Bouton, Champ, LienBouton } from "../../ui";

// Ouverte par le lien d'un message. Le jeton sert à l'envoi, pas à l'ouverture.
const route = useRoute();
const router = useRouter();
const token = route.query.jeton?.toString() ?? "";
const { data: registered } = useQuery(registration);
const { mutate, error, isPending } = useMutation({
  mutationFn: (form: FormData) => choosePassword(token, text(form, "password")),
  onSuccess: async () => {
    announce(t("Le mot de passe est enregistré. Connectez-vous avec lui."));
    await router.replace("/auth/connexion");
  },
});
const fieldError = computed(() => fieldsOf(error.value).password);
</script>

<template>
  <div class="porte">
    <h1>{{ t("Choisir un mot de passe") }}</h1>
    <form class="formulaire" @submit="mutate(sent($event))">
      <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
      <Champ
        nom="password"
        :libelle="t('Mot de passe')"
        type="password"
        :aide="t('12 caractères au moins. Une phrase convient bien.')"
        autocomplete="new-password"
        :erreur="fieldError"
      />
      <Bouton :en-cours="isPending">{{
        t("Enregistrer le mot de passe")
      }}</Bouton>
    </form>
    <div v-if="error && !fieldError" class="actions">
      <LienBouton
        v-if="registered?.open"
        to="/auth/inscription"
        genre="secondaire"
      >
        {{ t("Créer un compte") }}
      </LienBouton>
      <LienBouton to="/auth/mot-de-passe/oubli" genre="secondaire">
        {{ t("Mot de passe oublié") }}
      </LienBouton>
    </div>
  </div>
</template>
