<script setup lang="ts">
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { useRouter } from "vue-router";

import { {{display_functions}} } from "../../../api/display";
import { t } from "../../../api/language";
import { announce } from "../../../app/notice";
import { Alerte, Bouton, LienBouton } from "../../../ui";
import { remove } from "./data";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

const { id } = defineProps<{ id: string }>();
const queries = useQueryClient();
const router = useRouter();
const { data: item, error: loadError } = useQuery(itemOf(id));
const { mutate, error, isPending } = useMutation({
  mutationFn: () => remove(id),
  onSuccess: async () => {
    announce(t("L'élément est supprimé."));
    await router.push(PATH);
    queries.removeQueries({ queryKey: itemOf(id).queryKey });
    await queries.invalidateQueries({ queryKey: KEY });
  },
});
</script>

<template>
  <h1>{{ t("Supprimer cet élément ?") }}</h1>
  <Alerte v-if="error ?? loadError" genre="erreur">
    {{ (error ?? loadError)?.message }}
  </Alerte>
  <p v-if="!item && !loadError" role="status">{{ t("Chargement…") }}</p>
  <template v-if="item">
    <p>{{ t("Cette action est définitive.") }}</p>
    <dl class="valeurs">
{{vue_details}}    </dl>
    <div class="actions">
      <Bouton
        genre="danger"
        type="button"
        :en-cours="isPending"
        @click="mutate()"
      >
        {{ t("Supprimer l'élément") }}
      </Bouton>
      <LienBouton :to="PATH" genre="secondaire">{{ t("Garder l'élément") }}</LienBouton>
    </div>
  </template>
</template>
