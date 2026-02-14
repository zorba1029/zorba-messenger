# k8s/ — Kubernetes Manifests (Kustomize)

## Purpose
Kubernetes deployment manifests using Kustomize overlays for local (OrbStack), staging, and production (AWS EKS).

## Structure
```
k8s/
├── base/
│   ├── kustomization.yaml
│   ├── namespace.yaml
│   │
│   ├── infra/                    # Stateful infrastructure
│   │   ├── scylladb/
│   │   │   ├── statefulset.yaml
│   │   │   ├── service.yaml
│   │   │   └── configmap.yaml
│   │   ├── postgresql/
│   │   │   ├── statefulset.yaml
│   │   │   ├── service.yaml
│   │   │   └── init-db.sql       # Schema init
│   │   ├── redis/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── kafka/
│   │   │   ├── statefulset.yaml  # KRaft mode, no ZK
│   │   │   ├── service.yaml
│   │   │   └── topics-init.yaml  # Job: create topics
│   │   └── minio/
│   │       ├── deployment.yaml
│   │       ├── service.yaml
│   │       └── bucket-init.yaml  # Job: create bucket
│   │
│   ├── app/                      # Stateless application services
│   │   ├── api-gateway/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── connection-server/
│   │   │   ├── statefulset.yaml  # StatefulSet for stable pod names (server_id)
│   │   │   └── service.yaml      # Headless service
│   │   ├── message-router/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── presence-service/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── group-service/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── media-service/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── auth-service/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   ├── push-service/
│   │   │   ├── deployment.yaml
│   │   │   └── service.yaml
│   │   └── search-service/
│   │       ├── deployment.yaml
│   │       └── service.yaml
│   │
│   └── monitoring/
│       ├── prometheus/
│       └── grafana/
│
└── overlays/
    ├── local/                    # OrbStack / Mac M4
    │   ├── kustomization.yaml
    │   ├── resource-limits.yaml  # Low memory limits
    │   ├── scylladb-patch.yaml   # replicas: 1
    │   ├── kafka-patch.yaml      # single broker
    │   └── ingress-local.yaml    # localhost routing
    │
    ├── staging/
    │   ├── kustomization.yaml
    │   ├── scylladb-patch.yaml   # replicas: 3
    │   ├── hpa.yaml              # Horizontal Pod Autoscaler
    │   └── ingress-staging.yaml
    │
    └── production/
        ├── kustomization.yaml
        ├── scylladb-patch.yaml   # replicas: 6+
        ├── hpa.yaml              # Aggressive autoscaling
        ├── pdb.yaml              # PodDisruptionBudget
        ├── network-policy.yaml   # Restrict inter-service traffic
        └── ingress-prod.yaml     # ALB + ACM cert
```

## Local Resource Limits (M4 Max 32GB)
```yaml
# Total target: ~4-5GB for all K8s pods
ScyllaDB:     1 pod,  1GB mem, 1 CPU
PostgreSQL:   1 pod,  256MB mem, 0.5 CPU
Redis:        1 pod,  128MB mem, 0.25 CPU
Kafka:        1 pod,  1GB mem, 1 CPU
MinIO:        1 pod,  256MB mem, 0.25 CPU
Each app svc: 1 pod,  64-128MB mem, 0.25 CPU
Prometheus:   1 pod,  512MB mem, 0.5 CPU
Grafana:      1 pod,  256MB mem, 0.25 CPU
```

## Namespaces
- `msg-infra`: ScyllaDB, PostgreSQL, Redis, Kafka, MinIO
- `msg-app`: All application services
- `msg-monitoring`: Prometheus, Grafana

## Connection-Server: StatefulSet (not Deployment)
connection-server uses StatefulSet because each pod needs a stable identity for `server_id`:
```yaml
apiVersion: apps/v1
kind: StatefulSet
metadata:
  name: connection-server
spec:
  serviceName: connection-server  # headless service
  replicas: 2
  template:
    spec:
      containers:
      - name: connection-server
        env:
        - name: SERVER_ID
          valueFrom:
            fieldRef:
              fieldPath: metadata.name  # e.g., "connection-server-0"
```

## Kafka Topics Init Job
```yaml
apiVersion: batch/v1
kind: Job
metadata:
  name: kafka-topics-init
spec:
  template:
    spec:
      containers:
      - name: init
        image: apache/kafka:3.9.0
        command:
        - /bin/bash
        - -c
        - |
          kafka-topics.sh --create --topic messages.inbound --partitions 12 --replication-factor 1 --bootstrap-server kafka:9092
          kafka-topics.sh --create --topic messages.outbound --partitions 12 --replication-factor 1 --bootstrap-server kafka:9092
          kafka-topics.sh --create --topic notifications.pending --partitions 6 --replication-factor 1 --bootstrap-server kafka:9092
```

## Commands
```bash
# Local
kubectl apply -k k8s/overlays/local/
kubectl get pods -A
kubectl logs -f deployment/api-gateway -n msg-app
kubectl port-forward svc/api-gateway 9090:9090 -n msg-app
kubectl port-forward svc/grafana 3000:3000 -n msg-monitoring

# Staging/Prod
kubectl apply -k k8s/overlays/staging/
kubectl apply -k k8s/overlays/production/
```

## Docker Compose (Alternative for Early Dev)
For Phase 1-2, you can use docker-compose.dev.yml instead of K8s:
```bash
docker compose -f docker-compose.dev.yml up -d
# Runs: ScyllaDB, PostgreSQL, Redis, Kafka, MinIO
# App services run locally via `cargo run`
```

## IMPORTANT
- connection-server MUST be StatefulSet (stable server_id needed for Kafka routing)
- ScyllaDB MUST be StatefulSet with PersistentVolumeClaims
- Kafka in KRaft mode — NO ZooKeeper pods needed
- Local overlay uses minimal resources — don't copy prod resource limits
- Always test K8s changes locally (OrbStack) before pushing to staging
