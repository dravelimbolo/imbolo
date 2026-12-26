<script setup lang="ts">
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { computed } from "vue";
import { RouterLink, useRouter } from "vue-router";

{{errors_import}}{{input_import}}import { sent } from "../../../api/form";
import { t } from "../../../api/language";
import { announce } from "../../../app/notice";
import { Alerte, Bouton, {{components_import}}Icone, LienBouton } from "../../../ui";
import { read, save } from "./data";
import { {{choices_of}}itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

// Ajout ou modification, selon la présence d'un identifiant dans l'adresse.
const { id } = defineProps<{ id?: string }>();
const isNew = id === undefined;
const queries = useQueryClient();
const router = useRouter();
const {
  data: item,
  error: loadError,
  isFetchedAfterMount,
} = useQuery({ ...itemOf(id ?? ""), enabled: !isNew });
// Modifier une valeur gardée en mémoire effacerait les changements d'une autre personne.
const isLoading = computed(() => !isNew && !isFetchedAfterMount.value);
const { mutate, error, isPending } = useMutation({
  mutationFn: (form: FormData) => save(id, read(form)),
  onSuccess: async () => {
    await queries.invalidateQueries({ queryKey: KEY });
    announce(
      isNew ? t("L'élément est créé.") : t("Les modifications sont enregistrées."),
    );
    await router.push(PATH);
  },
});
{{vue_choices}}{{vue_errors}}</script>

<template>
  <p class="retour">
    <RouterLink :to="PATH"><Icone nom="arrow-left" />{{ t("{{title}}") }}</RouterLink>
  </p>
  <h1>{{ t("{{label}}") }} : {{ isNew ? t("ajout") : t("modification") }}</h1>
  <Alerte v-if="loadError" genre="erreur">{{ loadError.message }}</Alerte>
  <p v-if="isLoading" role="status">{{ t("Chargement…") }}</p>
  <form
    v-else-if="isNew || item"
    class="formulaire formulaire-large"
    @submit="mutate(sent($event))"
  >
    <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
{{vue_inputs}}    <div class="actions">
      <Bouton :en-cours="isPending">{{ t("Enregistrer l'élément") }}</Bouton>
      <LienBouton :to="PATH" genre="secondaire">{{ t("Annuler") }}</LienBouton>
    </div>
  </form>
</template>
