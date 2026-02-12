# Verdikt — Roadmap

## Vision

Verdikt est un outil SaaS payant de gestion et monitoring de tâches CRON pour projets PHP, Python et autres.
Il permet de partir d'un crontab existant ou d'en créer un, avec capture de logs, alertes, métriques et dashboard.
Préparé pour l'intégration IA avec collecte de datasets (consentement utilisateur).

---

## Architecture

```
┌─────────────────┐     HTTPS/gRPC      ┌──────────────────┐
│  Verdikt Agent  │ ──────────────────►  │   Verdikt API    │
│  (sur serveur   │  heartbeats, logs,   │   (Axum)         │
│   utilisateur)  │  metrics, exit codes │                  │
└─────────────────┘                      └────────┬─────────┘
                                                  │
                                         ┌────────┴─────────┐
                                         │   PostgreSQL     │
                                         │   + TimescaleDB  │
                                         │   (metrics)      │
                                         └────────┬─────────┘
                                                  │
┌─────────────────┐                      ┌────────┴─────────┐
│  Dashboard Web  │ ◄──────────────────  │   Redis          │
│  (Next.js)      │      REST API        │   (cache/queue)  │
└─────────────────┘                      └──────────────────┘
```

**Composants principaux :**

1. **Verdikt Agent** — binaire standalone installé sur les serveurs utilisateurs
   - Parse les crontabs existants
   - Wrap les commandes cron pour capturer logs, timing, exit codes
   - Envoie heartbeats et données à l'API
   - Peut créer/modifier des crontabs

2. **Verdikt API** — serveur central Axum (Rust)
   - Reçoit les données des agents
   - Gère l'authentification, les organisations, les API keys
   - Moteur d'alertes et de notifications
   - Stocke métriques et logs
   - Expose l'API REST pour le dashboard

3. **Verdikt Dashboard** — interface web Next.js/React
   - Vue d'ensemble de tous les jobs
   - Détail par job (logs, métriques, historique)
   - Configuration des alertes et notifications
   - Gestion des équipes et des serveurs

---

## Stack Technique

| Composant      | Technologie                           |
|----------------|---------------------------------------|
| Langage        | Rust (edition 2024, MSRV 1.85)       |
| API Backend    | Axum + Tower + SQLx                   |
| Base de données| PostgreSQL 16 + TimescaleDB           |
| Migrations     | SQLx migrate                          |
| Cache/Queue    | Redis                                 |
| Agent          | Binaire Rust (clap CLI)               |
| Dashboard      | Next.js 14, React, TailwindCSS        |
| Auth           | JWT (jsonwebtoken) + Argon2id         |
| Notifications  | Email (lettre), Slack, Webhooks, SMS  |
| Documentation  | utoipa (OpenAPI) + Swagger UI         |
| CI/CD          | GitHub Actions                        |
| Conteneurs     | Docker + Docker Compose               |
| Paiement       | Stripe                                |
| Qualité        | clippy, rustfmt, cargo-deny, cargo-audit |

---

## Runs (Étapes de développement)

### Run 1 : Fondations & Architecture (Rust)
- [x] Workspace Cargo (monorepo multi-crates)
- [x] Outils qualité : rustfmt, clippy (deny), cargo-deny, cargo-audit
- [x] Configuration TOML (config crate + environment overrides)
- [x] Modèles de base de données complets (SQLx + FromRow)
- [x] Sécurité : JWT (jsonwebtoken), Argon2id, API keys (HMAC-SHA256)
- [x] Schéma de consentement données/IA (RGPD)
- [x] API Axum : auth, jobs CRUD, endpoints agent
- [x] Agent : parser crontab, job wrapper, heartbeat, CLI (clap)
- [x] Migrations SQL (SQLx migrate)
- [x] Docker Compose (PostgreSQL+TimescaleDB, Redis)
- [x] Tests unitaires (crontab parser, job wrapper)
- [x] Roadmap détaillée

### Run 2 : Agent Core
- [ ] Parser crontab robuste (lecture/écriture crontab système)
- [ ] Support fichiers cron personnalisés (cron.yaml, cron.json)
- [ ] Job wrapper complet avec timeout et resource monitoring
- [ ] Système de heartbeats avec retry et buffering offline
- [ ] Protocole de communication Agent ↔ API (retry, circuit breaker)
- [ ] Auto-discovery des crontabs sur le serveur
- [ ] Distribution binaire (cargo-dist, cross-compilation)
- [ ] Tests d'intégration agent

### Run 3 : API Core & Authentification
- [ ] Système d'authentification complet (JWT + refresh tokens)
- [ ] Gestion des API Keys (création, révocation, scopes)
- [ ] CRUD complet des Jobs avec validation cron expressions
- [ ] Endpoint d'ingestion des logs
- [ ] Endpoint d'ingestion des heartbeats
- [ ] Gestion des organisations et membres
- [ ] Rate limiting (tower-governor)
- [ ] Tests API (axum::test + wiremock)

### Run 4 : Système d'Alertes
- [ ] Moteur de règles d'alertes (async task)
- [ ] Détection de jobs manquants (no silent failures)
- [ ] Alertes de performance (seuils automatiques et personnalisés)
- [ ] Grace periods et tolérance aux échecs
- [ ] Schedule tolerance (tolérance de retard)
- [ ] Canaux de notification : Email (lettre), Webhook, Slack
- [ ] Historique des alertes
- [ ] Tests du moteur d'alertes

### Run 5 : Métriques & Stockage
- [ ] Stockage time-series avec TimescaleDB hypertables
- [ ] Agrégation des métriques de performance (continuous aggregates)
- [ ] API de requête des métriques (filtres, agrégations)
- [ ] Politique de rétention des données (1 an par défaut)
- [ ] Export de métriques (CSV, JSON)
- [ ] Compression et archivage des anciennes données
- [ ] Tests métriques

### Run 6 : Dashboard Web
- [ ] Setup Next.js + TailwindCSS
- [ ] Page de login / inscription
- [ ] Dashboard principal (vue d'ensemble des jobs)
- [ ] Page détail job (logs, métriques, graphiques)
- [ ] Configuration des alertes (UI)
- [ ] Gestion des serveurs et agents
- [ ] Pages d'organisation / équipe
- [ ] Responsive design
- [ ] Tests E2E (Playwright)

### Run 7 : Préparation IA & Datasets
- [ ] Système de consentement utilisateur (opt-in granulaire)
- [ ] Pipeline d'anonymisation des données
- [ ] Catégories de données collectables :
  - Patterns d'exécution (horaires, durées, fréquences)
  - Patterns d'échecs (codes erreur, corrélations)
  - Tendances de performance (dégradation, pics)
- [ ] Export de datasets anonymisés
- [ ] Détection d'anomalies basique (statistical)
- [ ] Suggestions intelligentes (cron expressions)
- [ ] Interface de gestion du consentement dans le dashboard
- [ ] Conformité RGPD (droit à l'oubli, export données personnelles)

### Run 8 : Billing & SaaS
- [ ] Intégration Stripe (abonnements)
- [ ] Plans tarifaires :
  - **Free** : 5 jobs, 1 serveur, 7 jours de rétention
  - **Pro** : 50 jobs, 5 serveurs, 1 an de rétention, alertes avancées
  - **Business** : Illimité, multi-équipes, SLA, support prioritaire
  - **Enterprise** : Self-hosted, IA dédiée, SSO, audit logs
- [ ] Suivi de l'utilisation
- [ ] Enforcement des limites de plan
- [ ] Portail de facturation
- [ ] Webhooks Stripe (paiements, échecs, annulations)
- [ ] Période d'essai (14 jours)

### Run 9 : Fonctionnalités Avancées
- [ ] Gestion multi-serveurs (groupes, tags)
- [ ] Collaboration d'équipe (rôles, permissions RBAC)
- [ ] Constructeur d'expressions cron (UI visuelle)
- [ ] Dépendances entre jobs (DAG)
- [ ] Cron job templates (backups, cleanups, etc.)
- [ ] Intégrations : GitHub Actions, GitLab CI, Jenkins
- [ ] API publique documentée (OpenAPI via utoipa)
- [ ] SDK Rust, Python et PHP

### Run 10 : IA & Machine Learning
- [ ] Modèle de détection d'anomalies (entraîné sur datasets consentis)
- [ ] Prédiction de pannes (failure prediction)
- [ ] Alertes intelligentes (réduction du bruit)
- [ ] Recommandations d'optimisation de schedule
- [ ] Auto-remediation suggestions
- [ ] NLP pour création de crons en langage naturel
  ("tous les lundis à 8h" → "0 8 * * 1")
- [ ] Dashboard IA (insights automatiques)

### Run 11 : Polish & Lancement
- [ ] Documentation complète (docs site)
- [ ] Onboarding guidé (wizard d'installation)
- [ ] Optimisation des performances (benchmarks)
- [ ] Audit de sécurité
- [ ] Tests de charge (k6 / drill)
- [ ] Landing page marketing
- [ ] Programme beta
- [ ] Launch

---

## Modèle de consentement IA (RGPD)

```
Niveaux de consentement (opt-in) :

1. NONE        — Aucune donnée partagée (défaut)
2. ANONYMOUS   — Métriques agrégées anonymisées uniquement
3. PATTERNS    — Patterns d'exécution anonymisés
4. FULL        — Données complètes anonymisées (logs exclus)

Garanties :
- Opt-in explicite uniquement (jamais par défaut)
- Révocable à tout moment
- Suppression des données sous 30 jours après révocation
- Aucun log/contenu de sortie n'est jamais partagé
- Export des données personnelles sur demande
- Conformité RGPD / CCPA
```

---

## Modèle économique

| Plan       | Prix/mois | Jobs | Serveurs | Rétention | Alertes     |
|------------|-----------|------|----------|-----------|-------------|
| Free       | 0€        | 5    | 1        | 7 jours   | Email       |
| Pro        | 19€       | 50   | 5        | 1 an      | Multi-canal |
| Business   | 49€       | ∞    | ∞        | 1 an      | + SLA       |
| Enterprise | Sur devis | ∞    | ∞        | Custom    | + IA + SSO  |
