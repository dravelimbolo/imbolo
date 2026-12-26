<script setup lang="ts">
import { useQuery } from "@tanstack/vue-query";
{{vue_computed_import}}import { RouterLink } from "vue-router";

{{sheet_display_import}}import { t } from "../../../api/language";
{{role_import}}import { Alerte, Icone, LienBouton{{sheet_component}} } from "../../../ui";
import { nameOf } from "./data";
import { itemOf } from "./queries";
{{sheet_imports}}
const PATH = "/{{module}}/{{plural}}";

const { id } = defineProps<{ id: string }>();
const { data: item, error } = useQuery(itemOf(id));
{{vue_rights}}</script>

<template>
  <p class="retour">
    <RouterLink :to="PATH"><Icone nom="arrow-left" />{{ t("{{title}}") }}</RouterLink>
  </p>
  <Alerte v-if="error" genre="erreur">{{ error.message }}</Alerte>
  <p v-else-if="!item" role="status">{{ t("Chargement…") }}</p>
  <article v-if="item" class="{{sheet_class}}">
    {{vue_drawing}}
    <div class="fiche-texte">
      <h1>{{ nameOf(item) }}</h1>
{{vue_sheet}}      <div v-if="rights.change || rights.remove" class="actions">
        <LienBouton v-if="rights.change" :to="`${PATH}/${id}`">
          <Icone nom="pencil" />{{ t("Modifier") }}
        </LienBouton>
        <LienBouton
          v-if="rights.remove"
          :to="`${PATH}/${id}/suppression`"
          genre="secondaire"
        >
          <Icone nom="trash-2" />{{ t("Supprimer") }}
        </LienBouton>
      </div>
    </div>
  </article>
</template>
