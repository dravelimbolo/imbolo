<script setup lang="ts">
import { useMutation } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRouter } from "vue-router";

import { register } from "../../api/accounts";
import { fieldsOf } from "../../api/call";
import { sent, text } from "../../api/form";
import { t } from "../../api/language";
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
    announce(t("Le compte est créé. Connectez-vous."));
    await router.push("/auth/connexion");
  },
});
const errors = computed(() => fieldsOf(error.value));
</script>

<template>
  <MessageEnvoye v-if="isSuccess && sendsMessages" />
  <div v-else class="porte">
    <h1>{{ t("Créer un compte") }}</h1>
    <form class="formulaire" @submit="mutate(sent($event))">
      <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
      <Champ
        nom="email"
        :libelle="t('Adresse électronique')"
        type="email"
        :aide="t('Par exemple nom@exemple.fr')"
        autocomplete="username"
        :erreur="errors.email"
      />
      <p v-if="sendsMessages">
        {{
          t(
            "Vous choisirez votre mot de passe en ouvrant le lien envoyé à cette adresse.",
          )
        }}
      </p>
      <Champ
        v-else
        nom="password"
        :libelle="t('Mot de passe')"
        type="password"
        :aide="t('12 caractères au moins. Une phrase convient bien.')"
        autocomplete="new-password"
        :erreur="errors.password"
      />
      <Bouton :en-cours="isPending">
        {{ sendsMessages ? t("Recevoir le lien") : t("Créer mon compte") }}
      </Bouton>
    </form>
    <p>
      {{ t("Déjà inscrit ?") }}
      <RouterLink to="/auth/connexion">{{ t("Se connecter") }}</RouterLink>
    </p>
  </div>
</template>
