### Removing containers, images, networks and volumes, Compose down and scaling down (SPEC-0119, SPEC-0242).
### protected: bundled texts only

## The first Delete names what goes, the second one removes it.
containers-asks-remove = Press Delete again to remove { $name }
containers-asks-remove-image = Press Delete again to remove image { $name }
containers-asks-remove-network = Press Delete again to remove network { $name }
containers-asks-remove-volume = Press Delete again to remove volume { $name }
containers-asks-prune-containers = Prune { $n } containers: { $names } — press Delete again
containers-asks-prune-images = Prune { $n } images: { $names } — press Delete again
containers-asks-prune-networks = Prune { $n } networks: { $names } — press Delete again
containers-asks-prune-volumes = Prune { $n } volumes: { $names } — press Delete again

## Other keys pressed twice.
containers-asks-debug = Press g again to add a debug container to { $pod } (it stays in the pod until the pod is deleted)
containers-asks-scale = Scaling { $service } from { $now } to { $n } removes { $names } — press Enter again
containers-asks-replace = { $path } exists — press Enter again to replace it

## The entries of the menu that ask this way, and Compose up and down.
containers-asks-do-remove = Remove… (Delete twice)
containers-asks-do-prune = Prune… (Delete twice)
containers-asks-do-debug = Debug Container… (g twice)
containers-asks-do-up = Up (u)
containers-asks-do-down = Down (d)
