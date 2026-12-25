<script setup lang="ts">
import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query";
import { computed } from "vue";

import { chosenFile } from "../../../api/form";
import { t } from "../../../api/language";
{{role_import}}import { Alerte, Apercu, Bouton, Fichier, LienBouton } from "../../../ui";
import { addressOf, change, type FileField, files, isImage } from "./fichiers";
import { itemOf, KEY } from "./queries";

const PATH = "/{{module}}/{{plural}}";

const { id, champ } = defineProps<{ id: string; champ: FileField }>();
const queries = useQueryClient();
const { data: item, error: loadError, dataUpdatedAt } = useQuery(itemOf(id));
const file = computed(() => item.value?.[champ]);
const address = computed(() => addressOf(id, champ, dataUpdatedAt.value));
{{vue_rights}}const { mutate, error, isPending, isSuccess } = useMutation({
  mutationFn: (file: File | null) => change(id, champ, file),
  onSuccess: () => queries.invalidateQueries({ queryKey: KEY }),
});

function send(event: Event) {
  event.preventDefault();
  const form = event.currentTarget as HTMLFormElement;
  const file = chosenFile(form, "fichier");
  if (file) mutate(file, { onSuccess: () => form.reset() });
}
</script>

<template>
  <h1>{{ t("{{label}}") }} : {{ files[champ].label }}</h1>
  <Alerte v-if="error ?? loadError" genre="erreur">
    {{ (error ?? loadError)?.message }}
  </Alerte>
  <Alerte v-if="isSuccess" genre="succes">
    {{ t("Les modifications sont enregistrées.") }}
  </Alerte>
  <p v-if="!item && !loadError" role="status">{{ t("Chargement…") }}</p>
  <p v-if="item && !file">{{ t("Aucun fichier") }}</p>
  <template v-if="file">
    <Apercu v-if="isImage(file)" :adresse="address" :libelle="file.name" />
    <p>
      <a :href="address">{{ file.name }}</a>
    </p>
  </template>
  <template v-if="item && rights.change">
    <form class="formulaire" @submit="send">
      <Fichier nom="fichier" :libelle="t('Choisir un fichier')" />
      <div class="actions">
        <Bouton :en-cours="isPending">{{ t("Envoyer le fichier") }}</Bouton>
        <LienBouton :to="PATH" genre="secondaire">{{ t("Revenir à la liste") }}</LienBouton>
      </div>
    </form>
    <div v-if="file" class="actions">
      <Bouton
        genre="danger"
        type="button"
        :en-cours="isPending"
        @click="mutate(null)"
      >
        {{ t("Retirer le fichier") }}
      </Bouton>
    </div>
  </template>
</template>
