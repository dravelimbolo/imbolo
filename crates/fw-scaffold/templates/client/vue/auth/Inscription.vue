<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRouter } from "vue-router";

import { register } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { announce } from "../../app/notice";
import { sendsMessages } from "../../generated/settings";
import { Alerte, Bouton, Champ } from "../../ui";
import MessageEnvoye from "./MessageEnvoye.vue";

const router = useRouter();
const { mutate, error, isPending, isSuccess } = useMutation({
  mutationFn: (form: FormData) => {
    const email = text(form, "email");
    const password = text(form, "password");
    return register(sendsMessages ? { email } : { email, password });
  },
  onSuccess: async () => {
    if (sendsMessages) return;
    announce("Le compte est créé. Connectez-vous.");
    await router.push("/auth/connexion");
  },
});
const errors = computed(() => fieldsOf(error.value));
</script>

<template>
  <MessageEnvoye v-if="isSuccess && sendsMessages" />
  <template v-else>
    <h1>Créer un compte</h1>
    <form class="formulaire" @submit.prevent="mutate(sent($event))">
      <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
      <Champ
        nom="email"
        libelle="Adresse électronique"
        type="email"
        aide="Par exemple nom@exemple.fr"
        autocomplete="username"
        :erreur="errors.email"
      />
      <p v-if="sendsMessages">
        Vous choisirez votre mot de passe en ouvrant le lien envoyé à cette
        adresse.
      </p>
      <Champ
        v-else
        nom="password"
        libelle="Mot de passe"
        type="password"
        aide="12 caractères au moins. Une phrase convient bien."
        autocomplete="new-password"
        :erreur="errors.password"
      />
      <Bouton :en-cours="isPending">
        {{ sendsMessages ? "Recevoir le lien" : "Créer mon compte" }}
      </Bouton>
    </form>
    <p>
      Déjà inscrit ?
      <RouterLink to="/auth/connexion">Se connecter</RouterLink>
    </p>
  </template>
</template>
