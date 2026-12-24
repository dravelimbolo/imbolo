<script setup lang="ts">
import { useTemplateRef } from "vue";

import { t } from "../api/language";
import { project } from "../generated/project";
import Copie from "./Copie.vue";
import { line, steps } from "./steps";

const FILE = "client/src/pages/Accueil.vue";
const commands = useTemplateRef<HTMLElement[]>("commands");
const file = useTemplateRef<HTMLElement>("file");
</script>

<!-- Page de bienvenue, à remplacer par la vôtre. -->
<template>
  <div class="bienvenue">
    <div class="tete">
      <div class="enseigne">
        <span class="logotype" role="img" aria-label="Imbolo" />
        <span class="version">{{ project.version }}</span>
      </div>
      <nav class="liens" :aria-label="t('Ressources d\'Imbolo')">
        <a
          href="https://github.com/dravelimbolo/imbolo/blob/main/docs/README.md"
        >
          <span class="icone icone-documentation" />{{ t("Documentation") }}
        </a>
        <a href="https://github.com/dravelimbolo/imbolo">
          <span class="icone icone-code" />{{ t("Code source") }}
        </a>
      </nav>
    </div>

    <div class="depart">
      <div class="accueil">
        <h1>{{ t("Bienvenue dans") }} <span>Imbolo</span></h1>
        <p class="confirmation">
          <span class="icone icone-succes" />
          <span>
            {{ t("Votre application") }} <strong>{{ project.name }}</strong>
            {{ t("fonctionne.") }}
          </span>
        </p>
      </div>
      <div class="illustration">
        <div class="sceau">
          <div
            class="caiman"
            role="img"
            :aria-label="t('Le caïman à facettes d\'Imbolo se mord la queue.')"
          />
        </div>
      </div>
      <div class="vallee" />
    </div>

    <section class="etapes" aria-labelledby="titre-etapes">
      <h2 id="titre-etapes">{{ t("Prochaines étapes") }}</h2>
      <ol role="list">
        <li v-for="(step, index) in steps" :key="step.command">
          <span>{{ step.title }}</span>
          <code ref="commands"
            >{{ step.command
            }}<template v-if="step.option">
              {{ " "
              }}<span class="parametre">{{ step.option }}</span></template
            ></code
          >
          <Copie
            :text="line(step)"
            :name="t('Copier la commande {commande}', { commande: line(step) })"
            :done="t('Commande copiée.')"
            :source="commands?.[index] ?? null"
          />
        </li>
      </ol>
    </section>

    <section class="projet" aria-labelledby="titre-projet">
      <h2 id="titre-projet">{{ t("Votre projet") }}</h2>
      <dl>
        <div>
          <dt>{{ t("Architecture") }}</dt>
          <dd>{{ t(project.deployment) }}</dd>
        </div>
        <div>
          <dt>{{ t("Code") }}</dt>
          <dd>{{ t(project.code) }}</dd>
        </div>
        <div>
          <dt>{{ t("Base de données") }}</dt>
          <dd>{{ t(project.database) }}</dd>
        </div>
      </dl>
    </section>

    <section class="fichier" aria-labelledby="titre-fichier">
      <h2 id="titre-fichier">
        <span class="icone icone-fichier" />{{ t("Modifier cette page") }}
      </h2>
      <code ref="file">{{ FILE }}</code>
      <Copie
        :text="FILE"
        :name="t('Copier le chemin du fichier')"
        :done="t('Chemin copié.')"
        :source="file"
      />
    </section>
  </div>
</template>
