package database

import (
	"context"
	"slices"
	"time"

	"github.com/ThisIsHyum/OpenScheduleApi/internal/domain"

	"gorm.io/gorm"
	"gorm.io/gorm/clause"
)

type Replace struct {
	ID             uint
	Title          *string
	Cabinet        *string
	Teacher        *string
	Date           time.Time
	Order          uint `gorm:"column:lesson_order"`
	StudentGroupID uint
}

type ReplaceDb struct {
	db *gorm.DB
}

func NewReplaceDb(db *gorm.DB) *ReplaceDb {
	return &ReplaceDb{db: db}
}

func (r ReplaceDb) Add(ctx context.Context, replaces []domain.Replace) error {
	replaces = slices.DeleteFunc(replaces, func(replace domain.Replace) bool {
		return replace.StudentGroupID == 0
	})

	replaceModels := make([]Replace, 0, len(replaces))
	for _, replace := range replaces {
		replaceModels = append(replaceModels, Replace(replace))
	}
	return r.db.WithContext(ctx).
		Clauses(clause.OnConflict{
			Columns: []clause.Column{
				{Name: "student_group_id"},
				{Name: "date"},
				{Name: "lesson_order"},
			},
			DoUpdates: clause.AssignmentColumns([]string{
				"title", "cabinet", "teacher",
			}),
		}).Create(&replaceModels).Error
}

func (r ReplaceDb) GetForDate(ctx context.Context, groupID uint, date time.Time) ([]domain.Replace, error) {
	var replaceModels []Replace
	if err := r.db.WithContext(ctx).
		Where("date = ? AND student_group_id = ?",
			date.Format("2006-01-02"), groupID).Find(&replaceModels).Error; err != nil {
		return nil, err
	}
	replaces := make([]domain.Replace, 0, len(replaceModels))
	for _, replace := range replaceModels {
		replaces = append(replaces, domain.Replace(replace))
	}
	return replaces, nil
}

func (r ReplaceDb) GetForDates(ctx context.Context, groupID uint,
	start, end time.Time) ([]domain.Replace, error) {
	var replaceModels []Replace
	if err := r.db.WithContext(ctx).
		Where("date BETWEEN ? AND ? AND student_group_id = ?",
			start.Format("2006-01-02"), end.Format("2006-01-02"), groupID).
		Find(&replaceModels).Error; err != nil {
		return nil, err
	}
	replaces := make([]domain.Replace, 0, len(replaceModels))
	for _, replace := range replaceModels {
		replaces = append(replaces, domain.Replace(replace))
	}
	return replaces, nil
}
