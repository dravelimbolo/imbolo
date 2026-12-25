<script setup lang="ts">
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRoute, useRouter } from "vue-router";

import { nextPage, registration, signIn } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { optionalText, sent, text } from "../../api/form";
import { refreshLanguage, t } from "../../api/language";
import { SESSION } from "../../app/session";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";

const queries = useQueryClient();
const route = useRoute();
const router = useRouter();
const { data: registered } = useQuery(registration);
const { mutate, error, isPending } = useMutation({
  mutationFn: (form: FormData) =>
    signIn({
      email: text(form, "email"),
      password: text(form, "password"),
      code: optionalText(form, "code"),
    }),
  onSuccess: async (session) => {
    // Une session expirée a pu laisser les données d'une autre personne.
    queries.removeQueries({
      predicate: ({ queryKey }) => queryKey[0] !== SESSION[0],
    });
    queries.setQueryData(SESSION, session);
    const { searchParams } = new URL(route.fullPath, window.location.origin);
    await router.replace(nextPage(searchParams));
    refreshLanguage();
  },
});
const errors = computed(() => fieldsOf(error.value));
</script>

<template>
  <h1>{{ t("Se connecter") }}</h1>
  <form class="formulaire" @submit="mutate(sent($event))">
    <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
    <Champ
      nom="email"
      :libelle="t('Adresse électronique')"
      type="email"
      autocomplete="username"
      :erreur="errors.email"
    />
    <Champ
      nom="password"
      :libelle="t('Mot de passe')"
      type="password"
      autocomplete="current-password"
      :erreur="errors.password"
    />
    <details :open="errors.code ? true : undefined">
      <summary>{{ t("J'utilise la double authentification") }}</summary>
      <Champ
        nom="code"
        :libelle="t('Code')"
        :aide="t('Code à 6 chiffres du téléphone, ou code de secours')"
        autocomplete="one-time-code"
        :erreur="errors.code"
        facultatif
      />
    </details>
    <Bouton :en-cours="isPending">{{ t("Se connecter") }}</Bouton>
  </form>
  <p v-if="sendsMessages">
    <RouterLink to="/auth/mot-de-passe/oubli">{{
      t("Mot de passe oublié ?")
    }}</RouterLink>
  </p>
  <p v-if="registered?.open">
    {{ t("Pas encore de compte ?") }}
    <RouterLink to="/auth/inscription">{{ t("Créer un compte") }}</RouterLink>
  </p>
</template>
